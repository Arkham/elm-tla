module Main exposing (main)

import Browser
import Mochi


main : Program String Mochi.Model Mochi.Msg
main =
    Browser.element
        { init = \quoteUrl -> ( Mochi.init quoteUrl, Cmd.none )
        , update = Mochi.update
        , subscriptions = Mochi.subscriptions
        , view = Mochi.view
        }
