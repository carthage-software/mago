<?php

declare(strict_types=1);

final class ReferenceReturnHolder
{
    /** @var array<string, int> */
    public array $items = [];

    public function self(): self
    {
        return $this;
    }

    /**
     * @return array<string, int>
     */
    public function &items(): array
    {
        return $this->items;
    }

    /**
     * @return array<string, int>|null
     */
    public function &propertyThroughNullsafe(?ReferenceReturnHolder $holder): ?array
    {
        // @mago-expect analysis:invalid-return-statement
        return $holder?->self()->items;
    }

    /**
     * @return array<string, int>|null
     */
    public function &callThroughNullsafe(?ReferenceReturnHolder $holder): ?array
    {
        // @mago-expect analysis:invalid-return-statement
        return $holder?->self()->items();
    }

    /**
     * @return array<string, int>
     */
    public function &plainChain(ReferenceReturnHolder $holder): array
    {
        return $holder->self()->items;
    }
}
