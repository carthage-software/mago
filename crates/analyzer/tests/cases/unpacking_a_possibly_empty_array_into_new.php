<?php

declare(strict_types=1);

final class UnpackedIntoNoConstructor
{
}

/**
 * @param array<int, int> $maybe_empty
 * @param non-empty-list<int> $non_empty
 */
function unpacking_into_new(array $maybe_empty, array $non_empty): void
{
    $_ = new UnpackedIntoNoConstructor(...$maybe_empty);
    $_ = new stdClass(...$maybe_empty);
    $_ = new class(...$maybe_empty) {};

    // @mago-expect analysis:too-many-arguments
    $_ = new UnpackedIntoNoConstructor(...$non_empty);
}
