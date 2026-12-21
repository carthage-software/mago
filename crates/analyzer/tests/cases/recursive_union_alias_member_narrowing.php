<?php

declare(strict_types=1);

/**
 * @type Num array{number: int, type: 'number'}
 * @type Flag array{boolean: bool, type: 'boolean'}
 * @type Item array{name: string, type: 'item', value: Value}
 * @type Seq array{items: list<Item>, type: 'sequence'}
 * @type Value Num|Flag|Seq
 */
final class RecursiveUnionAliasNarrowing
{
    /**
     * @param Item $item
     */
    public function viaSwitch(array $item): void
    {
        $value = $item['value'];
        switch ($value['type']) {
            case 'number':
                $this->num($value);
                break;
            case 'boolean':
                $this->flag($value);
                break;
            case 'sequence':
                $this->seq($value);
                // @mago-expect analysis:possibly-invalid-argument
                $this->num($value);
                break;
        }
    }

    /**
     * @param Num $value
     */
    private function num(array $value): int
    {
        return count($value);
    }

    /**
     * @param Flag $value
     */
    private function flag(array $value): int
    {
        return count($value);
    }

    /**
     * @param Seq $value
     */
    private function seq(array $value): int
    {
        return count($value);
    }
}
