<?php

declare(strict_types=1);

abstract class StaticPropertyGuardBase
{
    public function label(): mixed
    {
        if (property_exists(static::class, 'label')) {
            return $this->label;
        }

        return null;
    }
}

final class StaticPropertyGuardChild extends StaticPropertyGuardBase
{
    public string $label = 'child';
}
