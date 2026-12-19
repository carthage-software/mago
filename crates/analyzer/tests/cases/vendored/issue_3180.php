<?php

declare(strict_types=1);

trait Issue3180Cache
{
    public function hits(): int
    {
        return static::$hits;
    }
}
