<?php

declare(strict_types=1);

class UninitializedStaticHolder
{
    protected static stdClass $shared;

    public function shared(): stdClass
    {
        if (!isset(static::$shared)) {
            static::$shared = new stdClass();
        }

        return static::$shared;
    }

    public function sharedOrNew(): stdClass
    {
        return self::$shared ?? new stdClass();
    }
}
