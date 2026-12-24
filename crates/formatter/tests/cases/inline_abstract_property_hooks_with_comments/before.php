<?php

interface HasValue
{
    public int $doc {
        /** @throws ReadFailed */
        get;
    }

    public int $line {
        // The getter.
        get;
        // The setter.
        set;
    }

    public int $afterHook {
        get; // The getter.
    }

    public int $afterBrace { // Read only.
        get;
    }

    public int $last {
        get;
        // No setter.
    }

    public int $multiline {
        /**
         * Reads the value.
         */
        get;
        /** @param int|string $value */
        set(int|string $value);
    }

    // Comments outside the hook list do not stop it from being inlined.
    public int $outside {
        get;
        set;
    } // After.
}
