<?php

declare(strict_types=1);

namespace IntegerStringAsAStringOffset;

/** @param decimal-int-string $digits */
function read(string $word, string $digits, int $i): string
{
    return $word['1'] . $word[' 2'] . $word['-1'] . $word[$digits] . $word[(string) $i];
}

/**
 * @template T of decimal-int-string
 *
 * @param T $digits
 */
function read_bound(string $word, string $digits): string
{
    return $word[$digits];
}

function check(string $word): string
{
    if (isset($word[' 2'])) {
        return $word[' 2'];
    }

    return $word['0'] ?? '';
}

function write(string $word): string
{
    $word['0'] = 'x';

    return $word;
}

/** @param '1'|'x' $offset */
function bad(string $word, string $offset): string
{
    return $word['1.5'] . $word[$offset]; // @mago-expect analysis:invalid-array-index(2)
}
