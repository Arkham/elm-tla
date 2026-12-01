module GameTest exposing (suite)

import Expect
import Game exposing (Dialogue(..), Effect(..), Event(..))
import Pet exposing (Hunger(..), Model(..), Speech(..))
import Quote
import Test exposing (Test, describe, test)


suite : Test
suite =
    describe "Talking to Mochi"
        [ test "only the first Talk starts a request" <|
            \() ->
                let
                    ( thinking, first ) =
                        Game.step (Send Pet.Talk) { pet = Alive Peckish Quiet, dialogue = LostThought }
                in
                Expect.equal ( FetchQuote, ( { pet = Alive Peckish Thinking, dialogue = Silent }, None ) )
                    ( first, Game.step (Send Pet.Talk) thinking )
        , test "the pet speaks after a reply" <|
            \() ->
                let
                    expected =
                        Quote.excerpt "Five short words for Mochi and a few more."
                            |> Maybe.map Spoke
                            |> Maybe.withDefault LostThought
                in
                Expect.equal ( { pet = Alive Full Quiet, dialogue = expected }, None )
                    (Game.step (Heard (Just "Five short words for Mochi and a few more.")) { pet = Alive Full Thinking, dialogue = Silent })
        , test "a failed quote lets the pet talk again" <|
            \() ->
                Expect.equal ( { pet = Alive Full Quiet, dialogue = LostThought }, None )
                    (Game.step (Heard Nothing) { pet = Alive Full Thinking, dialogue = Silent })
        , test "even a successful reply cannot wake a gone pet" <|
            \() ->
                Expect.equal ( { pet = Gone, dialogue = Silent }, None )
                    (Game.step (Heard (Just "Too late")) { pet = Gone, dialogue = Silent })
        ]
