<?php

declare(strict_types=1);

function elseif_polyfill_choice(string $value): string
{
    if (function_exists('elseif_polyfill_first')) {
        return (string) elseif_polyfill_first($value);
    } elseif (function_exists('elseif_polyfill_second')) {
        return (string) elseif_polyfill_second($value);
    }

    return $value;
}
