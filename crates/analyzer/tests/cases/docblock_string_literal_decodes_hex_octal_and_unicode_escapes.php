<?php

declare(strict_types=1);

/**
 * @param "\x41"|"\101"|"\u{1F600}" $s
 */
function docblock_escapes(string $s): void
{
    echo $s;
}

/**
 * @return "\xff"
 */
function docblock_hex_byte(): string
{
    return "\xff";
}

function docblock_escape_calls(): void
{
    docblock_escapes('A');
    docblock_escapes("\u{1F600}");
}
