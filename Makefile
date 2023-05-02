CFLAGS=-g -Wall -DNDEBUG -Wextra 
SRCS!=ls *.c
SERVER_BIN=collo

all: 
	cc $(CFLAGS) -o $(SERVER_BIN) $(SRCS) $(LDLIBS)
	

