<?php

declare(strict_types=1);

final class ReadonlyAssignedFirstInCondition
{
    public readonly bool $cache;

    public function __construct(bool $enabled)
    {
        if (($this->cache = $enabled) && $enabled) {
            return;
        }
    }
}

final class ReadonlyAssignedSecondInCondition
{
    public readonly int $value;

    public function __construct(bool $flag)
    {
        if ($flag && ($this->value = 1)) {
            return;
        }

        $this->value = 2;
    }
}

final class ReadonlyAssignedBeforeOr
{
    public readonly int $value;

    public function __construct(bool $flag)
    {
        // @mago-expect analysis:redundant-logical-operation,redundant-condition
        if (($this->value = 1) || $flag) {
            return;
        }
    }
}

final class ReadonlyAssignedTwice
{
    public readonly int $value;

    public function __construct(bool $flag)
    {
        if (($this->value = 1) && $flag) {
            echo 1;
        }

        // @mago-expect analysis:invalid-property-write
        $this->value = 2;
    }
}
