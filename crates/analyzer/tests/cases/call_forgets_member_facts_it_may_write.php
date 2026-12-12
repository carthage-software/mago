<?php

declare(strict_types=1);

function call_forgets_member_facts_touch(): void {}

final class CallForgetsMemberFactsOther
{
    public function touch(): void {}
}

final class CallForgetsMemberFacts
{
    public ?string $value = 'value';
    public static ?string $shared = 'shared';
    public CallForgetsMemberFactsOther $other;

    public function __construct()
    {
        $this->other = new CallForgetsMemberFactsOther();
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

        call_forgets_member_facts_touch();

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
}
