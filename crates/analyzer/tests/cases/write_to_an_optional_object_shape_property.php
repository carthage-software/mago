<?php

declare(strict_types=1);

/** @param object{p: int, q?: bool} $o */
function write_then_read(object $o): bool
{
    $o->q = true;

    return $o->q;
}

/** @param object{p: int, q?: bool} $o */
function read_without_write(object $o): null|bool
{
    // @mago-expect analysis:possibly-non-existent-property
    return $o->q;
}
