<?php

declare(strict_types=1);

final class DsHashableKey implements Ds\Hashable
{
    public function __construct(
        private string $name,
    ) {}

    public function equals($obj): bool
    {
        return $obj instanceof self && $obj->name === $this->name;
    }

    public function hash(): string
    {
        return $this->name;
    }
}
