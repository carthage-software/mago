<?php

declare(strict_types=1);

final class LoopChangedByUnnamedWrite
{
    private static ?string $last = null;

    public ?string $name = null;

    private static function setLast(): void
    {
        self::$last = 'a';
    }

    public function setName(): void
    {
        $this->name = 'a';
    }

    public static function staticCall(): void
    {
        self::$last = null;

        while (rand(0, 1)) {
            if (self::$last !== null) {
                echo self::$last;
            }

            self::setLast();
        }
    }

    public function callUserFunc(): void
    {
        $this->name = null;

        while (rand(0, 1)) {
            if ($this->name !== null) {
                echo $this->name;
            }

            call_user_func([$this, 'setName']);
        }
    }
}
