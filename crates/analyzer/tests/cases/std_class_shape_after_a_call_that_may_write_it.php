<?php

declare(strict_types=1);

function write(stdClass $o): void
{
    $o->r = 'a';
}

/** @pure */
function read(stdClass $o): bool
{
    return isset($o->r);
}

function after_a_writing_call(): void
{
    $s = (object) ['r' => []];
    write($s);
    if ($s->r === 'a') {
        echo 'written';
    }
}

function after_a_pure_call(): void
{
    $s = (object) ['r' => []];
    $_ = read($s);
    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:impossible-condition
    if ($s->r === 'a') {
        echo 'never';
    }
}
