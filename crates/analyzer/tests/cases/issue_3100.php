<?php

declare(strict_types=1);

function issue_3100_touch(): void {}

final class Issue3100Other
{
    public function touch(): void {}
}

final class Issue3100Session
{
    public ?string $value = 'value';
    public static ?string $shared = 'shared';
    public Issue3100Other $other;

    public function __construct()
    {
        $this->other = new Issue3100Other();
    }

    public function reset(): void
    {
        $this->value = null;
    }

    public function resetShared(): void
    {
        self::$shared = null;
    }

    public static function helper(): void {}

    public function instance_call_writes_static_property(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        $this->resetShared();

        // @mago-expect analysis:possibly-null-argument
        return strlen(self::$shared);
    }

    public function closure_writes_static_property(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        $reset = function (): void {
            self::$shared = null;
        };
        $reset();

        // @mago-expect analysis:possibly-null-argument
        return strlen(self::$shared);
    }

    public function first_class_callable_runs_on_this(): int
    {
        if ($this->value === null) {
            return 0;
        }

        $reset = $this->reset(...);
        $reset();

        // @mago-expect analysis:possibly-null-argument
        return strlen($this->value);
    }

    public function array_callback_runs_on_this(): int
    {
        if ($this->value === null) {
            return 0;
        }

        call_user_func([$this, 'reset']);

        // @mago-expect analysis:possibly-null-argument
        return strlen($this->value);
    }

    public function first_class_callable_callback_runs_on_this(): int
    {
        if ($this->value === null) {
            return 0;
        }

        call_user_func($this->reset(...));

        // @mago-expect analysis:possibly-null-argument
        return strlen($this->value);
    }

    public function closure_callback_writes_static_property(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        call_user_func(function (): void {
            self::$shared = null;
        });

        // @mago-expect analysis:possibly-null-argument
        return strlen(self::$shared);
    }

    public function function_call_keeps_static_facts(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        issue_3100_touch();

        return strlen(self::$shared);
    }

    public function other_instance_call_keeps_facts(self $peer): int
    {
        if ($this->value === null) {
            return 0;
        }

        $peer->reset();

        return strlen($this->value);
    }

    public function other_class_callable_keeps_facts(): int
    {
        if ($this->value === null) {
            return 0;
        }

        $touch = $this->other->touch(...);
        $touch();

        return strlen($this->value);
    }

    public function other_object_call_keeps_facts(): int
    {
        if ($this->value === null) {
            return 0;
        }

        $this->other->touch();

        return strlen($this->value);
    }

    public function new_instance_keeps_facts(): int
    {
        if ($this->value === null) {
            return 0;
        }

        new self();

        return strlen($this->value);
    }

    public function static_method_callable_keeps_facts(): int
    {
        if ($this->value === null) {
            return 0;
        }

        $helper = self::helper(...);
        $helper();

        return strlen($this->value);
    }

    /**
     * @param list<int> $ids
     */
    public function closures_that_write_nothing_keep_facts(array $ids): int
    {
        if (self::$shared === null) {
            self::$shared = 'shared';
        }

        if ($this->value === null) {
            return 0;
        }

        array_map(fn(int $id): int => $id * 2, $ids);
        usort($ids, static fn(int $a, int $b): int => $a <=> $b);
        $count = function (): int {
            return 1;
        };
        $count();

        return strlen(self::$shared) + strlen($this->value);
    }

    public function arrow_function_callback_writes_static_property(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        array_map(static fn(int $id): ?string => self::$shared = null, [1]);

        // @mago-expect analysis:possibly-null-argument
        return strlen(self::$shared);
    }

    public function static_method_callback_writes_static_property(): int
    {
        if (self::$shared === null) {
            return 0;
        }

        call_user_func([self::class, 'clearShared']);

        // @mago-expect analysis:possibly-null-argument
        return strlen(self::$shared);
    }

    public static function clearShared(): void
    {
        self::$shared = null;
    }
}
