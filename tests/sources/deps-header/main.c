#include <stdio.h>
#include <ncurses.h>
int main(void) { printf("deps-header ok (%s)\n", curses_version()); return 0; }
