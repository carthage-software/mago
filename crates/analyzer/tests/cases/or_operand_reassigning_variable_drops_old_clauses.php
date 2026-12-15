<?php

declare(strict_types=1);

/** @return non-empty-string|null */
function or_operand_get(string $name): null|string
{
    return $name === '' ? null : $name;
}

function or_operand_reassigns_variable(): void
{
    $tag = or_operand_get('a');
    $has = $tag !== null;

    if (($other = or_operand_get('c')) === null || ($tag = or_operand_get('b')) === 'b' || $has && $tag === null) {
        echo 1;
    }
}
