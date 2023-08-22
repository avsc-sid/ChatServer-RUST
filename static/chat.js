// these represent the first byte of the messages that will be sent
const Server = {
    RELAYED_MESSAGE: 0,
    IS_ALIVE: 1,
    JUMP_TO_START: 2,
    LOAD_MORE_MESSAGES: 3
};

// dynamically assign the websocket url
const websocketUrl = ((window.location.protocol === "https:") ? "wss://" : "ws://") 
	+ window.location.host + "/chat/ws";
let socket = new WebSocket(websocketUrl);
let user = {};

setupConnection();

function setupConnection() {
	socket = new WebSocket(websocketUrl);

	socket.onmessage = function(e) {
		console.log("websocket message event: '" + e.data + "'");
	}

	socket.onclose = function() {
		// recreate websocket
		ws = null
		setTimeout(setupConnection, 5000);
	} 
} 

document.getElementById("send").addEventListener("click", () => {
	socket.send(Server.RELAYED_MESSAGE + JSON.stringify({content: document.getElementById("message").textContent}))
})