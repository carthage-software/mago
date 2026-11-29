<?php

declare(strict_types=1);

/** @method void greet(string $name = null) */
final class MethodTagNullDefault
{
    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

function method_tag_null_default(MethodTagNullDefault $m): void
{
    $m->greet(null);
    $m->greet('a');
}
