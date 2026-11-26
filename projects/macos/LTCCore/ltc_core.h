// C interface of the Rust core: src/ffi.rs at the repository root, which documents each function.
// Arguments and results are JSON in NUL-terminated UTF-8 strings. A config is the JSON of the core's Config.
// Every result is {"ok": value} or {"error": message} and must be freed with ltc_string_free.
// ltc_write_file and ltc_read_file block until the file is written or read.

#ifndef LTC_CORE_H
#define LTC_CORE_H

char *_Nonnull ltc_default_config(void);
char *_Nonnull ltc_describe(const char *_Nonnull config);
char *_Nonnull ltc_write_file(const char *_Nonnull config, const char *_Nonnull path);
char *_Nonnull ltc_read_file(const char *_Nonnull path);
void ltc_string_free(char *_Nullable text);

#endif
