#ifndef SWIFT_DEEPFILTERNET_H
#define SWIFT_DEEPFILTERNET_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

void *dfn_create(const char *model_path, int32_t sample_rate, int32_t channels);
void dfn_destroy(void *ctx);
int32_t dfn_process_f32(void *ctx, const float *input, int32_t sample_count, float *output);
int32_t dfn_process_file(void *ctx, const char *input_path, const char *output_path);
int32_t dfn_last_error_message(void *ctx, char *buffer, int32_t buffer_len);

#ifdef __cplusplus
}
#endif

#endif
