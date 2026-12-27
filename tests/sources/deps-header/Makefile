# Projet qui ne déclare rien : il faut lire l'erreur du compilateur (ncurses.h manquant).
PREFIX ?= /usr/local
deps-header: main.c
	cc -o deps-header main.c -lncursesw
install: deps-header
	install -Dm755 deps-header $(DESTDIR)$(PREFIX)/bin/deps-header
