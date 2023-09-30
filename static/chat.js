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
let messages = document.getElementById("messageContainer"); // selects where messages are supposed to go
let messageInput = document.getElementById("message"); // selects message field so 'Enter' can be a keypress
let send = document.getElementById("send"); // selects send button to emulate key press
let reconnectButton = document.getElementById("reconnect"); // selects reconnect to enable disable button as needed
let replyTo = null;

// first, convert the timestamps to localtime that have been generated and placed for us by the server

let previous = new Date(1970, 1, 1);

for (let i = 0; i < messages.children.length; i++) {
	let text = messages.children[i].children[0].textContent;
	let current = new Date(parseInt(text) * 1000);

	if (previous.getDate() < current.getDate() ||
		previous.getMonth() < current.getMonth() ||
		previous.getFullYear() < current.getFullYear()) {

		let date = document.createElement("i");
		date.textContent = current.toString();

		messages.insertBefore(date, messages.children[i - 1]);
		i++;
		previous = current;
	} 

	messages.children[i].children[0].textContent = current.toLocaleTimeString();
} 

setupConnection();

// colors in the database are stored as integers so converting to rgb is necessary
function toColor(num) {
    num >>>= 0;
    let b = num & 0xFF,
        g = (num & 0xFF00) >>> 8,
        r = (num & 0xFF0000) >>> 16;
    return "rgb(" + [r, g, b].join(",") + ")";
}

function attemptReply(msgId, msgAuthor) {
	replyTo = msgId;
	messageInput.focus();
	messageInput.select();
	messageInput.placeholder = "Replying to " + msgAuthor;
}

function setupConnection() {
	socket = new WebSocket(websocketUrl);

	socket.onopen = () => {
		reconnectButton.disabled = false;
		reconnectButton.textContent = "Reconnect";

		// scroll to the bottom, see latest messages
		window.scrollTo(0, document.body.scrollHeight);
	};

	socket.onmessage = (event) => {
		console.log("websocket message event: '" + event.data + "'");
		switch (event.data.charAt(0)) {
			case Messages.RELAY_MESSAGE:
				const message = JSON.parse(event.data.substring(1));

				// the only messages the server sends will be messages from other users
				messageElement = document.createElement("li");
				messageElement.id = message["id"];

				// Date class interprets the timestamp as milliseconds
				messageElement.innerHTML = `<button class="timestamp" onclick="attemptReply(${message["id"]}, '${message["authorName"]}')">${new Date(message["timestamp"] * 1000).toLocaleTimeString()}</button> <span class="author" style="color: ${toColor(message["authorColor"])}" data="${message["authorId"]}">${message["authorName"]}</span>: ${message["content"]}`;

				// append to messages
				messages.appendChild(messageElement);

				// scroll to the latest message and reset field
				window.scrollTo(0, document.body.scrollHeight);
				break;
			default:
				console.log("Don't know how to handle this message.");
		}
	};

	socket.onclose = () => {
		// recreate websocket
		ws = null;
		setTimeout(setupConnection, 5000);
	};
} 

send.addEventListener("click", () => {
	if (messageInput.value != "") {
		socket.send(Messages.RELAY_MESSAGE + JSON.stringify({
			content: messageInput.value,
			repliedTo: replyTo
		}));
		messageInput.value = "";
		messageInput.placeholder = "Enter a message";
		replyTo = null;
	} 
});

reconnectButton.addEventListener("click", () => {
	reconnectButton.textContent = "Connecting...";
	reconnectButton.disabled = true;
	// refer to onclose event handler
	socket.close();
});

// listen for keypresses so we can record 'Enter'
messageInput.addEventListener("keypress", function(event) {
	if (event.key === "Enter") {
		event.preventDefault(); // cancel default operation
		send.click();
	}
});

// automatic focus on message field if you start typing
document.body.addEventListener("keydown", function(event) {
	messageInput.focus();
});
