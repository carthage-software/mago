<?php

class Page
{
    public function render($search_btn)
    {
        print div(ob_get_clean() . div($search_btn, ['class' => 'criteria_element mb-3 row']), [
            'class' => 'container-fluid',
        ]);

        print [
            'first' => $first_value,
            'second' => $second_value,
            'third' => $third_value,
            'fourth' => $fourth_value,
            'fifth' => 5,
        ];

        print <<<HTML
            <div></div>
            HTML;

        print
            // comment
            div($search_btn, $first_value);

        echo div($search_btn, $first_value), $second_value;

        print
            $first_value
                . ' some long string literal '
                . $second_value
                . ' some other long string literal '
                . $third_value;

        include $this->locate('some/long/template/directory/name.html.php', [
            'first' => $first_value,
            'second' => $second_value,
        ]);

        include_once $this->locate('some/long/template/directory/name.html.php', [
            'first' => $first_value,
            'second' => $second_value,
        ]);

        $config = require $this->locate('some/long/config/directory/name.php', [
            'first' => $first_value,
            'second' => $second_value,
        ]);

        return require_once $this->locate('some/long/config/directory/name.php', [
            'first' => $first_value,
            'second' => $second_value,
        ]);
    }
}
