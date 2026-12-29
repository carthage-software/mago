<?php

$name = ($user = find())->name;
$name = ($user = find())?->name;
$first = ($list = all())[0];
($list = all())[] = 1;
$value = ($class = resolve())::$value;
$value = ($class = resolve())::VALUE;
$object = new ($class = resolve())();
$call = ($callback = resolve())(...);
$call = ($user = find())->save(...);
$call = ($class = resolve())::make(...);
$name = ($user ??= find())->name;
$first = ($text .= suffix())[0];
$value = $list[($index = next_index())];
$value = ($user = find())->profile->name;
$value = ($user = find())->profile()->name;
