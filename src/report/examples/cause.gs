function read(name) {
	try {
		return [1, 2, 3].slice(0, 9);
	} catch (error) {
		throw new Error(`can't load the level "${name}"`, error);
	}
}

function update(delta) {
	read("caves");
}
