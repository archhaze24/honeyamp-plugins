#include <libretro.h>
#include <string.h>

/* One core per native job. No pointers into the core survive a callback. */
static const char *directory;
static uint16_t buttons;
static bool failed, rgb565, quit;
static uint16_t *pixels;
static int16_t *samples;
static size_t capacity, used;

static void discard_log(enum retro_log_level level, const char *fmt, ...) {
    (void)level;
    (void)fmt;
}

static bool environment(unsigned cmd, void *data) {
    switch (cmd) {
    case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
        ((struct retro_log_callback *)data)->log = discard_log;
        return true;
    case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
        if (*(enum retro_pixel_format *)data != RETRO_PIXEL_FORMAT_RGB565)
            return false;
        rgb565 = true;
        return true;
    case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
    case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
        *(const char **)data = directory;
        return true;
    case RETRO_ENVIRONMENT_GET_VARIABLE: {
        struct retro_variable *var = data;
        var->value = strcmp(var->key, "prboom-resolution") == 0 ? "320x200" : NULL;
        return var->value != NULL;
    }
    case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
        *(bool *)data = false;
        return true;
    case RETRO_ENVIRONMENT_SHUTDOWN:
        quit = true;
        return true;
    default:
        return false;
    }
}

static void video(const void *src, unsigned w, unsigned h, size_t pitch) {
    if (!pixels || !src || !rgb565 || w != 320 || h != 200 || pitch < 640) {
        failed = true;
        return;
    }
    for (unsigned y = 0; y < h; ++y)
        memcpy(pixels + y * w, (const uint8_t *)src + y * pitch, 640);
    pixels = NULL;
}

static size_t audio(const int16_t *src, size_t count) {
    if (!samples || !src || count > (capacity - used) / 2) {
        failed = true;
        return 0;
    }
    memcpy(samples + used, src, count * 2 * sizeof(*src));
    used += count * 2;
    return count;
}

static void sample(int16_t left, int16_t right) {
    int16_t pair[] = { left, right };
    audio(pair, 1);
}

static void poll_input(void) {}

static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id) {
    return port == 0 && device == RETRO_DEVICE_JOYPAD && index == 0 &&
           id < 16 && (buttons & (1u << id));
}

bool game_open(const char *dir, const char *path, double *fps, double *rate) {
    struct retro_game_info info = { .path = path };
    struct retro_system_av_info av = {0};
    directory = dir;
    failed = rgb565 = quit = false;
    retro_set_environment(environment);
    retro_set_video_refresh(video);
    retro_set_audio_sample(sample);
    retro_set_audio_sample_batch(audio);
    retro_set_input_poll(poll_input);
    retro_set_input_state(input);
    retro_init();
    retro_set_controller_port_device(0, RETRO_DEVICE_JOYPAD);
    if (!retro_load_game(&info)) {
        retro_deinit();
        return false;
    }
    retro_get_system_av_info(&av);
    *fps = av.timing.fps;
    *rate = av.timing.sample_rate;
    return true;
}

int game_step(uint16_t keys, uint16_t *frame, size_t length, int16_t *pcm, size_t limit) {
    if (length != 320 * 200)
        return -1;
    buttons = keys;
    pixels = frame;
    samples = pcm;
    capacity = limit;
    used = 0;
    retro_run();
    if (pixels)
        failed = true;
    pixels = NULL;
    samples = NULL;
    if (quit)
        return -2;
    return failed ? -1 : (int)used;
}

void game_close(void) {
    retro_unload_game();
    retro_deinit();
    directory = NULL;
}
