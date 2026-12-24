<?php

declare(strict_types=1);

function invoke_directly(callable $o): void
{
    if (is_object($o)) {
        $o->__invoke();
    }
}

/** @param callable(int): string $fn */
function keeps_the_signature(callable $fn): string
{
    if (is_object($fn)) {
        return $fn(42);
    }

    return '';
}
