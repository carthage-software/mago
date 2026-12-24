<?php

declare(strict_types=1);

class SelfCombinedWithStaticStaysSelf
{
    private static null|self $instance = null;

    public function pick(bool $c, self $other): static
    {
        $v = $c ? $other : $this;
        // @mago-expect analysis:less-specific-return-statement
        return $v;
    }

    public function pickOther(bool $c, self $other): self
    {
        return $c ? $this : $other;
    }

    public static function cached(): static
    {
        $v = self::$instance ??= new static();
        // @mago-expect analysis:less-specific-return-statement
        return $v;
    }

    final public function __construct() {}
}

final class SelfCombinedWithStaticStaysSelfFinal
{
    private static null|self $instance = null;

    public static function cached(): static
    {
        /** @var static */
        return self::$instance ??= new self();
    }
}
