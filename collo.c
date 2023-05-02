#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
#include <err.h>

#include <sys/types.h>
#include <sys/socket.h>
#include <arpa/inet.h>
#include <netinet/in.h>

//void usage(void);

int
main(int argc, char *argv[])
{
	int rc; // this will be reserved memory to check for errors
	const char *errstr; // this is for strtonum(3)
	struct sockaddr_in socket; // this is the socketess to run on

	if (argc == 1) {
		// default port
		socket.sin_port = htons(80);
		socket.sin_addr.s_addr = htonl(INADDR_ANY);
	}

	// parse the next argument into port.
	if (argc >= 2) {
		socket.sin_port = htons(strtonum(argv[2], 0, USHRT_MAX, &errstr)); // there are only 0-USHRT_MAX ports
		if (errstr != NULL)
			errx(1, "Can't parse port:  %s", errstr);

		socket.sin_addr.s_addr = htonl(INADDR_ANY);
	}
	
	// and if there is an ip as well...
	if (argc == 3) {
		rc = inet_pton(AF_INET, argv[2], &(socket.sin_addr));
		if (rc == 0)
			errx(1, "Can't parse IP");
		// TODO: IPv6 support
	}
		
	
	
	char *str;
	inet_ntop(AF_INET, &(socket.sin_addr), str, INET_ADDRSTRLEN);
	printf("%s:%d\n", str, socket.sin_port);
	
	return 0;
}
