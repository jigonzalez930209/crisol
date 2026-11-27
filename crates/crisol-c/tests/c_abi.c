#include <stdio.h>
#include <string.h>
#include "crisol.h"

#ifndef CRISOL_VERSION
#error "CRISOL_VERSION must name the crate version"
#endif

int main(void) {
    const char *spec = "{\"version\":1,\"widgets\":[{\"kind\":\"label\",\"text\":\"before\",\"size\":13.0,\"tone\":\"default\",\"strong\":false}]}";
    CrisolHost *invalid = crisol_host_new("\xff");
    if (invalid != NULL) {
        fprintf(stderr, "invalid utf-8 was accepted\n");
        return 1;
    }
    if (crisol_last_error()[0] == '\0') {
        fprintf(stderr, "invalid utf-8 did not set an error\n");
        return 1;
    }
    CrisolHost *host = crisol_host_new(spec);
    if (!host) {
        fprintf(stderr, "new: %s\n", crisol_last_error());
        return 1;
    }
    if (crisol_host_apply_patch(host, "{\"op\":\"set\",\"path\":\"/widgets/0/text\",\"value\":\"after\"}") != 0) {
        fprintf(stderr, "patch: %s\n", crisol_last_error());
        return 1;
    }
    char *current = crisol_host_spec(host);
    if (!current || !strstr(current, "after")) {
        fprintf(stderr, "spec: %s\n", current ? current : crisol_last_error());
        return 1;
    }
    crisol_string_free(current);
    char *events = crisol_host_frame(host);
    if (!events || strcmp(events, "[]") != 0) {
        fprintf(stderr, "frame: %s\n", events ? events : crisol_last_error());
        return 1;
    }
    crisol_string_free(events);
    char *schema = crisol_host_schema();
    if (!schema || !strstr(schema, "HostSpec")) {
        fprintf(stderr, "schema\n");
        return 1;
    }
    crisol_string_free(schema);
    if (strcmp(crisol_host_version(), CRISOL_VERSION) != 0) {
        fprintf(stderr, "version: %s != %s\n", crisol_host_version(), CRISOL_VERSION);
        return 1;
    }
    crisol_host_free(host);
    puts("c abi ok");
    return 0;
}
