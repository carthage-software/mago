<?php

declare(strict_types=1);

final class ReadonlyReferenceHolder
{
    public int $mutable = 0;

    public function __construct(
        public readonly int $fixed,
    ) {}
}

/**
 * @return list<int>
 */
function reference_to_readonly_in_array(ReadonlyReferenceHolder $holder): array
{
    // @mago-expect analysis:invalid-property-write
    return [&$holder->fixed];
}

/**
 * @return list<int>
 */
function reference_to_mutable_in_array(ReadonlyReferenceHolder $holder): array
{
    return [&$holder->mutable];
}
