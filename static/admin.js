const Table = {
	DELETE_BUTTON : 0,
	USERNAME : 1,
	COLOR : 2,
	PASSWORD : 3,
	STATUS : 4,
	DESCRIPTION : 5
} 

const Request = {
	UPDATE : 0,
	CREATE : 1,
	DELETE : 2
} 

function update() {
	let userTable = document.getElementById("userTable");
	let editedAnything = false;
	let data; // store the json here before pushing to server

	// iterate, but skip over column title and delete button
	// and last row to make new
	for (var i = 1; i < userTable.rows.length - 1; i++) {
		// delete button contains the ID
		let id = userTable.rows[i].cells[Table.DELETE_BUTTON].firstChild.id;
		// store the value in here as cache
		let value;

		if ((value  = userTable.rows[i].cells[Table.USERNAME].firstChild.value) != "") {
			editedAnything = true;
			data[id + "username"] = value;
		} 

		if ((value  = userTable.rows[i].cells[Table.COLOR].firstChild.value) != "" && !isNaN(value)) {
			editedAnything = true;
			data[id + "color"] = value;
		} 

		if ((value  = userTable.rows[i].cells[Table.PASSWORD].firstChild.value) != "") {
			editedAnything = true;
			// hashy thingy wher
			data[id + "password"] = value;
		} 

		if ((value  = userTable.rows[i].cells[Table.STATUS].firstChild.value) != "" && !isNaN(value)) {
			editedAnything = true;
			data[id + "status"] = value;
		} 

		if ((value  = userTable.rows[i].cells[Table.DESCRIPTION].firstChild.value) != "") {
			editedAnything = true;
			data[id + "description"] = value;
		} 
	} 

	if (!editedAnything) {
		return;
	} 

	console.log(data);
} 
