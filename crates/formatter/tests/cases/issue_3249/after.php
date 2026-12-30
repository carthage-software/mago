<?php

while (false !== $line = next_line()) {
    echo $line;
}

if (!$user = find()) {
    return;
}

if (null === ($user = find())) {
    return;
}

if (!($user = find()) || !$group = $user->group()) {
    return;
}

if (!($user = find()) && $strict) {
    return;
}

if (false !== ($line = next_line()) || $strict) {
    return;
}

$a = $b ? $c = 1 : $d = 2;
$a = ($b = $c) ? 1 : 2;
$a = $b ?: $c = 2;
$a = $b && $c = $d and $e = 1;
$a = clone ($b = $c);
$a = [...$b = $c, ...($d = $e)];
$a = -$b = 3;
