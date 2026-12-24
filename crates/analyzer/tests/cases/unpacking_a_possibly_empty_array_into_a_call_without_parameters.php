<?php

declare(strict_types=1);

function unpacked_into_nothing(): void
{
}

final class UnpackedIntoNoParameters
{
    public function run(): void
    {
    }
}

/**
 * @param array<int, int> $maybe_empty
 * @param non-empty-list<int> $non_empty
 */
function unpacking_into_calls(array $maybe_empty, array $non_empty, UnpackedIntoNoParameters $object): void
{
    unpacked_into_nothing(...$maybe_empty);
    $object->run(...$maybe_empty);

    // @mago-expect analysis:too-many-arguments
    unpacked_into_nothing(...$non_empty);
}
