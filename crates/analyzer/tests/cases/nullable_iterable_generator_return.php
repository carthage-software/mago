<?php

declare(strict_types=1);

final class NullableIterableGenerator
{
    /**
     * @return iterable<int, int>|null
     */
    public function ids(): ?iterable
    {
        yield 1;
    }

    /**
     * @return iterable<int, int>|null
     */
    public function wrongValue(): ?iterable
    {
        // @mago-expect analysis:invalid-yield-value-type
        yield 'a';
    }
}
