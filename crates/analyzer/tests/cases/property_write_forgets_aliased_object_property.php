<?php

declare(strict_types=1);

final class AliasedPropertyHolder
{
    public string $state = '';

    public ?string $label = null;

    public function compare(AliasedPropertyHolder $other): void
    {
        if ($this->state === 'a') {
            return;
        }

        $other->state = 'a';

        if ($this->state === 'a') {
            echo 1;
        }
    }

    public function label(AliasedPropertyHolder $other): string
    {
        if ($this->label === null) {
            return '';
        }

        $other->label = null;

        return $this->label; // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    }

    public function unrelated(AliasedPropertyOther $other): string
    {
        if ($this->label === null) {
            return '';
        }

        $other->label = null;

        return $this->label;
    }
}

final class AliasedPropertyOther
{
    public ?string $label = null;
}
