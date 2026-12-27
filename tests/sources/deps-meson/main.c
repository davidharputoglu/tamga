#include <stdio.h>
#include <glib.h>
int main(void) { printf("deps-meson ok (glib %u.%u)\n", glib_major_version, glib_minor_version); return 0; }
