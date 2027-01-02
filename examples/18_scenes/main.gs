// Where the game begins. What it is made of is in the folders beside this: a class in `entities` or `scenes` is named
// like its file, and what an object of a map is called there as its kind is one of these classes.
import { game } from "lumen:scene";
import { purse } from "./scripts/purse";

game.title = "Scenes";
game.first = "title";
game.add(purse);
