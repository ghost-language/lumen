//! `lumen:scene`: what a game is made of. The classes are written in Ghost, in `scene.gs` beside
//! this, so that a game can extend them. Here is what they can't do themselves.

use crate::bind;
use crate::engine::Engine;
use crate::folders::{self, ENTITIES, MAPS, Missing, SCENES, SPRITES, Sought};
use crate::tilemap::Tilemap;
use ghost_lang::fault::{Fault, Kind};
use ghost_lang::host::{Answer, Call, Kept, Module, Value};
use std::path::Path;
use std::rc::Rc;

const CODE: &str = include_str!("scene.gs");

/// A mistake in a game that something here came upon, and not a call of its own.
fn mistake(message: String, help: String) -> Box<Fault> {
    Box::new(Fault::new(Kind::Value, message).with_help(help))
}

fn kept(call: &Call, index: usize) -> Answer<Kept> {
    match call.value(index)? {
        Value::Kept(kept) => Ok(kept),
        _ => Err(call.refuse(index, "an instance")),
    }
}

/// The path from the folder of the game that a program imports a file by, or opens it.
fn from_folder(engine: &Engine, path: &Path) -> String {
    let path = path.strip_prefix(&engine.folder).unwrap_or(path);
    path.to_string_lossy().replace('\\', "/")
}

fn map(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Map(pairs.into_iter().map(|(name, it)| (name.to_owned().into(), it)).collect())
}

/// Finds one of the files that a scene or a sprite may have. Only that there are several is wrong.
fn maybe(engine: &Engine, sought: &Sought, name: &str) -> Answer<Option<String>> {
    match folders::find(engine, sought, name) {
        Ok(path) => Ok(Some(from_folder(engine, &path))),
        Err(Missing::Nothing(_)) => Ok(None),
        Err(missing) => {
            let (message, help) = missing.words(sought, name);
            Err(mistake(message, help))
        }
    }
}

/// What a scene is made of: a map, a class, or both.
fn scene_named(engine: &Engine, call: &Call) -> Answer<Value> {
    let name = call.string(0)?;
    let (at, file) = (maybe(engine, &MAPS, name)?, maybe(engine, &SCENES, name)?);
    if at.is_none() && file.is_none() {
        let nearly = [&MAPS, &SCENES].map(|it| folders::find(engine, it, name).err());
        let nearly = nearly.into_iter().flatten().find(|it| *it != Missing::Nothing(None));
        let message = format!("can't find the scene `{name}`");
        let help = match nearly {
            Some(Missing::Nothing(Some(meant))) => format!("did you mean `{meant}`?"),
            _ => format!("it is `{name}.map` or `{name}.gs` in the folder `scenes`, or both"),
        };
        return Err(mistake(message, help));
    }
    let last = Path::new(name).file_name().unwrap_or_default().to_string_lossy();
    Ok(map([
        ("name", name.to_owned().into()),
        ("map", at.map_or(Value::Null, Into::into)),
        ("file", file.map_or(Value::Null, Into::into)),
        ("kind", folders::class_name(&last).into()),
    ]))
}

/// The file with the class that the kind of an object names.
fn entity_file(engine: &Engine, call: &Call) -> Answer<Value> {
    let (kind, object, scene) = (call.string(0)?, call.string(1)?, call.string(2)?);
    let name = folders::file_name(kind);
    folders::find(engine, &ENTITIES, &name).map(|path| from_folder(engine, &path).into()).map_err(
        |missing| {
            let (_, help) = missing.words(&ENTITIES, &name);
            let message =
                format!("can't find the entity `{kind}`, which `{object}` is on `{scene}`");
            mistake(message, help)
        },
    )
}

/// A class that a file exports.
fn class_in(call: &mut Call) -> Answer {
    let (file, name) = (call.string(0)?.to_owned(), call.string(1)?.to_owned());
    call.import(file.strip_suffix(".gs").unwrap_or(&file), &name)
}

/// The class of an instance, and the names of that and of those that it extends.
fn classes_of(call: &mut Call) -> Answer {
    let classes = call.classes_of(&kept(call, 0)?);
    let names: Vec<String> = classes.iter().map(|(name, _)| name.clone()).collect();
    let class = classes.into_iter().next().map_or(Value::Null, |(_, class)| class);
    Ok(Value::List(vec![class, bind::list(names)]))
}

/// The sprite with the name of a class, or of the first one above it that has one.
fn sprite_named(engine: &Engine, call: &Call) -> Answer<Value> {
    let Value::List(names) = call.value(0)? else { return Err(call.refuse(0, "a list")) };
    for name in names {
        let Value::String(name) = name else { continue };
        if name == "Entity" {
            break;
        }
        if let Some(path) = maybe(engine, &SPRITES, &folders::file_name(&name))? {
            return Ok(path.into());
        }
    }
    Ok(Value::Null)
}

/// Gives an instance the value that was set for it, and says for whom if that is wrong.
fn give(call: &mut Call) -> Answer {
    let (it, name, value) = (kept(call, 0)?, call.string(1)?.to_owned(), call.value(2)?);
    let owner = call.string(3)?.to_owned();
    match call.set(&it, &name, value) {
        Ok(()) => Ok(Value::Null),
        Err(mut fault) => {
            fault.message = format!("can't set `{name}` of `{owner}`: {}", fault.message);
            Err(fault)
        }
    }
}

/// What a value is called in a report.
fn describe(call: &mut Call) -> Answer {
    let value = call.value(0)?;
    if let Value::Kept(kept) = &value
        && let Some((name, _)) = call.classes_of(kept).first()
    {
        return Ok(format!("the same `{name}`").into());
    }
    let what = match value {
        Value::Null => "`null`",
        Value::Bool(_) => "a boolean",
        Value::Integer(_) | Value::Decimal(_) => "a number",
        Value::String(_) => "a string",
        Value::List(_) => "a list",
        Value::Map(_) => "a map",
        _ => "that",
    };
    Ok(what.to_owned().into())
}

/// Which of some boxes touch each other, as pairs of their numbers in the list. Each is where
/// it stands, its width and its height.
fn touching(call: &Call) -> Answer<Value> {
    let Value::List(all) = call.value(0)? else { return Err(call.refuse(0, "a list")) };
    let number = |it: &Value| match it {
        Value::Integer(it) => *it as f64,
        Value::Decimal(it) => *it,
        _ => 0.0,
    };
    let boxes: Vec<[f64; 4]> = all
        .iter()
        .map(|it| {
            let Value::List(sides) = it else { return [0.0; 4] };
            let side = |at: usize| sides.get(at).map_or(0.0, number);
            let [x, y, width, height] = [0, 1, 2, 3].map(side);
            [x - width / 2.0, y - height, x + width / 2.0, y]
        })
        .collect();
    let pairs = pairs(&boxes).into_iter();
    Ok(bind::list(pairs.map(|(one, other)| bind::list([one as i64, other as i64]))))
}

/// Goes over the boxes from left to right and only compares those that are above each other, so
/// that many of them side by side cost little.
fn pairs(boxes: &[[f64; 4]]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|one, other| boxes[*one][0].total_cmp(&boxes[*other][0]));
    let (mut open, mut pairs): (Vec<usize>, Vec<(usize, usize)>) = (Vec::new(), Vec::new());
    for it in order {
        let [left, top, right, bottom] = boxes[it];
        open.retain(|other| boxes[*other][2] > left);
        for other in &open {
            let [from, above, _, below] = boxes[*other];
            if top < below && above < bottom && from < right {
                pairs.push((it.min(*other), it.max(*other)));
            }
        }
        open.push(it);
    }
    // In the order that they are in the game, whatever their places.
    pairs.sort_unstable();
    pairs
}

pub fn module(engine: &Rc<Engine>) -> Module {
    let with = |run: fn(&Engine, &Call) -> Answer<Value>| {
        let engine = engine.clone();
        move |call: &mut Call| run(&engine, call)
    };
    let for_run = engine.clone();
    Module::new("scene")
        .written(CODE, &["Scene", "Entity", "Script", "Camera", "game"])
        .inside("sceneNamed", 1, with(scene_named))
        .inside("entityFile", 3, with(entity_file))
        .inside("spriteNamed", 1, with(sprite_named))
        .inside("classIn", 2, class_in)
        .inside("classesOf", 1, classes_of)
        .inside("give", 4, give)
        .inside("describe", 1, describe)
        .inside("touching", 1, |call| touching(call))
        .inside("objectsOf", 1, |call| Ok(call.object::<Tilemap>(0)?.objects()))
        .inside("wrong", 2, |call| {
            Err(mistake(call.string(0)?.to_owned(), call.string(1)?.to_owned()))
        })
        .inside("run", 2, move |call| {
            *for_run.scenes.borrow_mut() = Some([kept(call, 0)?, kept(call, 1)?]);
            Ok(Value::Null)
        })
}

#[cfg(test)]
mod tests;
