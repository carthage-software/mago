<?php

declare(strict_types=1);

/** @ignore-nullable-return */
function maybe_numbers(): ?array
{
    return mt_rand(0, 1) === 1 ? [1] : null;
}

function real_maybe_numbers(): ?array
{
    return mt_rand(0, 1) === 1 ? [1] : null;
}

function groups(SimpleXMLElement $node): array
{
    return (array) $node->group; // @mago-expect analysis:invalid-type-cast
}

function numbers(): array
{
    return (array) maybe_numbers();
}

function real_numbers(): array
{
    return (array) real_maybe_numbers(); // @mago-expect analysis:invalid-type-cast
}
