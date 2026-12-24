<?php

declare(strict_types=1);

final class DeprecatedHookedSet
{
    /** @deprecated */
    public string $name = '' {
        set {
            $this->name = strtolower($value);
        }
    }
}

final class DeprecatedHookedGet
{
    /** @deprecated */
    public string $name = '' {
        get => $this->name;
    }

    public function read(): string
    {
        return $this->name;
    }
}
