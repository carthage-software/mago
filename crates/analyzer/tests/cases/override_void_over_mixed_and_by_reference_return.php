<?php

declare(strict_types=1);

class OverrideReturnParent
{
    public function mixed(): mixed
    {
        return 1;
    }

    public function nullable(): null|int
    {
        return 1;
    }

    public function untyped()
    {
    }

    /**
     * @return array<int>
     */
    public function &reference(): array
    {
        static $values = [];

        return $values;
    }

    /**
     * @return array<int>
     */
    public function value(): array
    {
        return [];
    }
}

class OverrideReturnChild extends OverrideReturnParent
{
    // @mago-expect analysis:incompatible-return-type
    public function mixed(): void
    {
    }

    // @mago-expect analysis:incompatible-return-type
    public function nullable(): void
    {
    }

    public function untyped(): void
    {
    }

    // @mago-expect analysis:incompatible-return-type
    /**
     * @return array<int>
     */
    public function reference(): array
    {
        return [];
    }

    /**
     * @return array<int>
     */
    public function &value(): array
    {
        static $values = [];

        return $values;
    }
}

class OverrideReturnNever extends OverrideReturnParent
{
    public function mixed(): never
    {
        exit(1);
    }
}
