class Enemy {
	health = 3;
	hurt(amount) {
		this.health -= amount;
		if (this.health < 0) { this.die(); }
	}
	die() { return this.helth.floor(); }
}

let hit = function(enemy) { enemy.hurt(5); };

function update(delta) { hit(new Enemy()); }
