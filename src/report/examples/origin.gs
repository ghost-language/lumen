let enemies = [{ "x": 1 }, { "x": 2 }];

function nearest(x) {
	for (let enemy in enemies) {
		if (enemy.x > x) { return enemy; }
	}
	return null;
}

function update(delta) {
	let target = nearest(10);
	let away = 100 * delta;

	target.x = target.x + away;
}
