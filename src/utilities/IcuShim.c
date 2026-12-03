/* Windows ICU, from the Windows SDK's own <icu.h>, which declares the unversioned symbols the OS ships. It is kept in C
 * and in its own library so that the SDK's header is included nowhere else. */
#include <icu.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

/* A source converter and a target converter, opened together and reused across calls. */
typedef struct {
    UConverter* source;
    UConverter* target;
} RpgmdecIcuPair;

/* Opens a converter pair from `from` to `to`. Returns NULL and sets `status` when either one can't be opened. */
void* rpgmdec_icu_open(const char* from, const char* to, int32_t* status) {
    UErrorCode error = U_ZERO_ERROR;
    RpgmdecIcuPair* pair = malloc(sizeof *pair);

    if (pair == NULL) {
        *status = U_MEMORY_ALLOCATION_ERROR;
        return NULL;
    }

    pair->source = ucnv_open(from, &error);
    pair->target = U_SUCCESS(error) ? ucnv_open(to, &error) : NULL;

    if (U_SUCCESS(error)) {
        ucnv_setToUCallBack(pair->source, UCNV_TO_U_CALLBACK_STOP, NULL, NULL, NULL, &error);
        ucnv_setFromUCallBack(pair->target, UCNV_FROM_U_CALLBACK_STOP, NULL, NULL, NULL, &error);
    }

    if (U_FAILURE(error)) {
        if (pair->target != NULL) {
            ucnv_close(pair->target);
        }

        if (pair->source != NULL) {
            ucnv_close(pair->source);
        }

        free(pair);
        *status = (int32_t)error;
        return NULL;
    }

    return pair;
}

/* Converts `input` with an opened pair, writing into `out`. Returns 0 on success. Input that doesn't convert is an
 * error (U_INVALID_CHAR_FOUND and friends). Returns a positive ICU error, including U_BUFFER_OVERFLOW_ERROR when `out`
 * is too small; the caller then retries with a larger `out`. */
int32_t rpgmdec_icu_convert(
    void* handle,
    const uint8_t* input,
    size_t input_length,
    uint8_t* out,
    size_t out_capacity,
    size_t* out_length
) {
    RpgmdecIcuPair* pair = handle;
    UErrorCode status = U_ZERO_ERROR;

    /* A call that failed partway can leave the converters mid-character. */
    ucnv_reset(pair->source);
    ucnv_reset(pair->target);

    const char* source_pointer = (const char*)input;
    const char* source_limit = (const char*)input + input_length;
    char* target_pointer = (char*)out;
    const char* target_limit = (const char*)out + out_capacity;

    /* Flushing makes the last character come out even if the source ends in a stateful sequence. */
    ucnv_convertEx(
        pair->target,
        pair->source,
        &target_pointer,
        target_limit,
        &source_pointer,
        source_limit,
        NULL,
        NULL,
        NULL,
        NULL,
        1,
        1,
        &status
    );
    *out_length = (size_t)(target_pointer - (char*)out);

    return (int32_t)status;
}

void rpgmdec_icu_close(void* handle) {
    RpgmdecIcuPair* pair = handle;
    ucnv_close(pair->target);
    ucnv_close(pair->source);
    free(pair);
}

const char* rpgmdec_icu_error_name(int32_t status) {
    return u_errorName((UErrorCode)status);
}
