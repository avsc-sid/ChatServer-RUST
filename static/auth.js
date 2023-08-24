// this is javascript code

const Request = {
	AUTH_GET_SALT : 0,
	AUTH_GET_TOKEN : 1,
	AUTH_REGISTER : 2,
	AUTH_LOGOUT : 3
};

const COOKIE_EXPIRE = 2592000; // 30 days
var passWrongTimes = 0;
var bcrypt = dcodeIO.bcrypt;

// this function logs you out
function logout() {
	fetch("/auth", { method: "POST", body: `${Request.AUTH_LOGOUT}` });
	window.location.href = "/";
} 

// this function requests a token and stores it in cookies.
function requestToken() {
	if (document.cookie.includes("token=")) {
		return;
	}

	const username = document.getElementById("username");
	const password = document.getElementById("password");
	const failed = document.getElementById("failed");
			
	if (passWrongTimes > 5) {
		failed.textContent = "You have tried to login too many times!";
		return;
	}

	let redirectWhere = new URLSearchParams().get("redirectTo"); // value in url params redirectTo
	let salt;
	let hashedPassword;
	let token;
			
	// first obtain the salt from the server to hash with
	salt = fetch("/auth", { method: "POST", body: `${Request.AUTH_GET_SALT}${username.value}` })
		.then((data) => data.json())
		.then((data) => {
			salt = data["salt"];
			// if there is no salt, quit
			if (!salt) {
				console.log("salt failed")
				failed.textContent = `Incorrect username or password (${++passWrongTimes})`;
				return;
			}

			// hash password with the salt
			hashedPassword = bcrypt.hashSync(password.value, salt);

			console.log(hashedPassword)

			// obtain the token
			fetch("/auth", { method: "POST", body: `${Request.AUTH_GET_TOKEN}${JSON.stringify({
				"username" : username.value,
				"password" : hashedPassword
			})}` })
				.then(res => res.json())
				.then(data => {
					token = data["token"];
								
					// if there is no token, quit
					if (!token) {
						console.log("token failed")
						failed.textContent = `Incorrect username or password (${++passWrongTimes})`;
						return;
					}

					// set the cookie and return to value of redirectTo
					redirectWhere = new URLSearchParams(window.location.search).get("redirectTo");
					console.log(redirectWhere)
					window.location.href = redirectWhere || "/";
				});
		});
}

// this function registers a new user for you, awaiting manual approval
function register() {
	// user, color, password, salt, description 
} 
