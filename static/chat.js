// these represent the first byte of the messages that will be sent, NOT RECIEVED
const Messages = {
    RELAY_MESSAGE: '0',
    IS_ALIVE: '1',
    JUMP_TO_START: '2',
    LOAD_MORE_MESSAGES: '3'
};

// dynamically assign the websocket url
const websocketUrl = ((window.location.protocol === "https:") ? "wss://" : "ws://") 
	+ window.location.host + "/chat/ws";

let socket = new WebSocket(websocketUrl);
let messages = document.getElementById("messages"); // selects where messages are supposed to go
let message = document.getElementById("message"); // selects message field so 'Enter' can be a keypress
let send = document.getElementById("send"); // selects send button to emulate key press
let reconnectButton = document.getElementById("reconnect"); // selects reconnect to enable disable button as needed

setupConnection();

function setupConnection() {
	socket = new WebSocket(websocketUrl);

	socket.onmessage = function(event) {
		console.log("websocket message event: '" + event.data + "'");
		switch (event.data.charAt(0)) {
			case Messages.RELAY_MESSAGE:
				const message = JSON.parse(event.data.substring(1));

				// the only messages the server sends will be messages from other users
				messageElement = document.createElement("li");
				messageElement.id = message.id;
				messageElement.innerHTML = message.content;

				// append to messages
				messages.appendChild(messageElement);

				// scroll to the latest message and reset field
				window.scrollTo(0, document.body.scrollHeight);
				break;
			default:
				console.log("Don't know how to handle this message.");
		}
	}

	socket.onclose = function() {
		// disable the button
		reconnectButton.disabled = true;
		reconnectButton.textContent = "Connecting...";

		// recreate websocket
		ws = null;
		setTimeout(setupConnection, 5000);

		// enable the button again
		reconnectButton.disabled = false;
		reconnectButton.textContent = "Reconnect";
	} 
} 

function reconnect() {
	// rest of handling happens when the onclose event is fired
	socket.close();
}

function sendMessage() {
	if (message.value != "") {
		socket.send(Messages.RELAY_MESSAGE + JSON.stringify({
			content: document.getElementById("message").value
		}));
	} 
	message.value = "";
}

// listen for keypresses so we can record 'Enter'
message.addEventListener("keypress", function(event) {
	if (event.key === "Enter") {
		event.preventDefault(); // cancel default operation
		send.click();
	}
});

// automatic focus on message field if you start typing
document.body.addEventListener("keydown", function(event) {
	message.focus();
});
