const Table = {
	DELETE_BUTTON : 0,
	USERNAME : 1,
	COLOR : 2,
	PASSWORD : 3,
	SALT : 4,
	STATUS : 5,
	DESCRIPTION : 6
} 

const Request = {
	UPDATE : 0,
	CREATE : 1,
	DELETE : 2
} 

const HASH_ITERATIONS = 10;

var bcrypt = dcodeIO.bcrypt;
let userTable = document.getElementById("userTable");

// hide the salt column using js cuz noscript is weird
for (var i = 0; i < userTable.rows.length - 1; i++) {
	userTable.rows[i].children[4].hidden = true;
} 

async function update() {
	let editedAnything = false;
	let data = {}; // store the json here before pushing to server

	// iterate, but skip over column title and delete button
	// and last row to make new
	for (var i = 1; i < userTable.rows.length - 1; i++) {
		// delete button contains the ID
		let id = userTable.rows[i].cells[Table.DELETE_BUTTON].firstChild.id;
		// store the value in here as cache
		let value;
		let user = {}; // another json object per user

		if ((value  = userTable.rows[i].cells[Table.USERNAME].firstChild.value) != "") {
			editedAnything = true;
			user["username"] = value;
		} 

		if ((value  = userTable.rows[i].cells[Table.COLOR].firstChild.value) != "") {
			value = value.charAt(0) == '#' ? value.substring(1) : value;
			if (value != userTable.rows[i].cells[Table.COLOR].firstChild.placeholder) {
				editedAnything = true;
				user["color"] = parseInt("0x" + value);
			} 
		} 

		if ((value  = userTable.rows[i].cells[Table.PASSWORD].firstChild.value) != "") { editedAnything = true; // since this is the password, we need to take some extra care and do some hashing.
			user["salt"] = bcrypt.genSaltSync(HASH_ITERATIONS);
			user["password"] = bcrypt.hashSync(value, user["salt"]);
		} 

		if ((value  = userTable.rows[i].cells[Table.STATUS].firstChild.value) != "" && !isNaN(value)) {
			editedAnything = true;
			user["status"] = parseInt(value);
		} 

		if ((value  = userTable.rows[i].cells[Table.DESCRIPTION].firstChild.value) != "") {
			editedAnything = true;
			user["description"] = value;
		} 

		data[id] = user;
	} 

	if (!editedAnything) {
		return;
	} 

	await fetch("/admin", { method: "POST", body: Request.UPDATE + JSON.stringify(data)});
	location.reload();
} 

async function deleteUser(id) {
	await fetch("/admin", { method: "POST", body: `${Request.DELETE}${id}` });
	location.reload();
} 

async function createUser() {
	let name = document.getElementById("name"); // username
	let color = document.getElementById("color"); // color of username
	let password = document.getElementById("password"); // password to be hashed
	let userStatus = document.getElementById("status"); // status
	let description = document.getElementById("description"); // their description
	let salt = bcrypt.genSaltSync(HASH_ITERATIONS); // generate the salt

	if (isNaN(color.value) || isNaN(userStatus.value)) {
		console.log("invalid");
		return;
	} 

	// hash the password
	let hashedPassword = bcrypt.hashSync(password.value, salt);

	// send prefix over as username, server will handle it
	await fetch("/admin", { method: "POST", body: `${Request.CREATE}${JSON.stringify({
		"username" : name.value, 
		"password" : hashedPassword,
		"color" : parseInt(color.value),
		"description" : description.value,
		"status" : parseInt(userStatus.value),
		"salt" : salt
	})}` });
	location.reload();
}

function clearDescription(id) {
	for (var i = 1; i < userTable.rows.length - 1; i++) {
		if (userTable.rows[i].children[DELETE_BUTTON].firstChild.id == id) {
			userTable.rows[i].children[DESCRIPTION].firstChild.value = "";
		} 
	} 
} 
