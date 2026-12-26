cmake_minimum_required(VERSION 3.10)
project(cmake-essai VERSION 3.1.4 LANGUAGES C)
add_executable(cmake-essai main.c)
install(TARGETS cmake-essai DESTINATION bin)
