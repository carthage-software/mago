<?php

declare(strict_types=1);

final class ReadonlyCloneIncrement
{
    public readonly int $version;

    public function __construct()
    {
        $this->version = 1;
    }

    public function __clone()
    {
        $this->version++;
    }
}

final class ReadonlyCloneCompound
{
    public readonly int $version;

    public function __construct()
    {
        $this->version = 1;
    }

    public function __clone()
    {
        $this->version += 2;
        // @mago-expect analysis:invalid-property-write
        $this->version = 5;
    }
}

final class ReadonlyCloneIncrementTwice
{
    public readonly int $version;

    public function __construct()
    {
        $this->version = 1;
    }

    public function __clone()
    {
        $this->version++;
        // @mago-expect analysis:invalid-property-write
        $this->version++;
    }

    public function bump(): void
    {
        // @mago-expect analysis:invalid-property-write
        $this->version++;
    }
}
