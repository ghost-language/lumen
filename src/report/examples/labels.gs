let player = { "x": 40, "speed": 120, "name": "Robin" };

function update(delta) {
	player.x += player.speed * delta;
	let score = player.x + player.name;
	return score;
}
