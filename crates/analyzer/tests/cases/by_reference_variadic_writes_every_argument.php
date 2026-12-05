<?php

declare(strict_types=1);

function bump(int &...$items): void
{
    foreach ($items as &$i) {
        $i++;
    }
}

function rename_all(string $prefix, string &...$names): void
{
    foreach ($names as &$name) {
        $name = $prefix . $name;
    }
}

function bumped(): void
{
    $a = 1;
    $b = 2;
    $c = 3;
    bump($a, $b, $c);
    if ($b === 2 || $c === 3) {
        echo 'unchanged';
    }
}

function renamed(): void
{
    $first = 'a';
    $second = 'b';
    rename_all('x', $first, $second);
    if ($second === 'b') {
        echo 'unchanged';
    }
}
